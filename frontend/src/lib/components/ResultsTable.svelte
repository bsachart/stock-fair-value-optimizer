<script lang="ts">
  import type { PredictionResult } from '$lib/types';
  import * as Table from '$lib/components/ui/table';
  import { Badge } from '$lib/components/ui/badge';
  import { ScrollArea } from '$lib/components/ui/scroll-area';
  import { cn } from '$lib/utils';

  let { results = [] }: { results: PredictionResult[] } = $props();
</script>

<ScrollArea class="h-[600px] pr-4">
  <Table.Root>
    <Table.Header>
      <Table.Row>
        <Table.Head>Ticker</Table.Head>
        <Table.Head>Model</Table.Head>
        <Table.Head class="text-right">T+1 Prediction</Table.Head>
        <Table.Head class="text-right">T+7 Prediction</Table.Head>
        <Table.Head>Status</Table.Head>
      </Table.Row>
    </Table.Header>
    <Table.Body>
      {#each results as res}
        <Table.Row>
          <Table.Cell class="font-medium">{res.ticker}</Table.Cell>
          <Table.Cell
            class="text-xs text-muted-foreground truncate max-w-[150px]"
            title={res.model}
          >
            {res.model.split('/').pop()}
          </Table.Cell>
          <Table.Cell
            class={cn(
              'text-right font-mono',
              res.predicted_t1d_return > 0
                ? 'text-green-600'
                : res.predicted_t1d_return < 0
                  ? 'text-red-600'
                  : '',
            )}
          >
            {(res.predicted_t1d_return * 100).toFixed(2)}%
          </Table.Cell>
          <Table.Cell
            class={cn(
              'text-right font-mono',
              res.predicted_t7d_return > 0
                ? 'text-green-600'
                : res.predicted_t7d_return < 0
                  ? 'text-red-600'
                  : '',
            )}
          >
            {(res.predicted_t7d_return * 100).toFixed(2)}%
          </Table.Cell>
          <Table.Cell>
            {#if res.cached}
              <Badge variant="outline">Cached</Badge>
            {:else}
              <Badge variant="default">New</Badge>
            {/if}
          </Table.Cell>
        </Table.Row>
        <Table.Row class="bg-muted/30">
          <Table.Cell
            colspan={5}
            class="text-xs italic text-muted-foreground py-2 px-4 leading-relaxed"
          >
            <span class="font-bold not-italic mr-2">Reasoning:</span>
            {res.reasoning}
          </Table.Cell>
        </Table.Row>
      {/each}
    </Table.Body>
  </Table.Root>
</ScrollArea>
