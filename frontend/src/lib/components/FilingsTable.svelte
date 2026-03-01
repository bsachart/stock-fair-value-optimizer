<script lang="ts">
  import {
    createTable,
    FlexRender,
    getCoreRowModel,
    getSortedRowModel,
    getFilteredRowModel,
    type ColumnDef,
    type SortingState,
  } from '@tanstack/svelte-table';
  import * as Table from '$lib/components/ui/table';
  import { cn } from '$lib/utils';
  import { ArrowUpDown } from 'lucide-svelte';
  import type { FilingRecord } from '$lib/types';

  let {
    filings = [],
    onRowClick,
  }: {
    filings: FilingRecord[];
    onRowClick?: (filing: FilingRecord) => void;
  } = $props();

  let sorting = $state<SortingState>([{ id: 'filing_date', desc: true }]);

  const columns: ColumnDef<FilingRecord>[] = [
    {
      accessorKey: 'ticker',
      header: 'Ticker',
    },
    {
      accessorKey: 'filing_date',
      header: 'Date',
    },
    {
      accessorKey: 'earnings_time',
      header: 'Time',
      cell: (info) => {
        const val = info.getValue() as string;
        return val === 'PRE_MARKET' ? 'Pre-Market' : 'Post-Market';
      },
    },
    {
      accessorKey: 'actual_t1d_return',
      header: 'T+1 Day',
    },
    {
      accessorKey: 'actual_t7d_return',
      header: 'T+7 Day',
    },
  ];

  const table = createTable({
    get data() {
      return filings;
    },
    columns,
    state: {
      get sorting() {
        return sorting;
      },
    },
    onSortingChange: (updater: any) => {
      if (typeof updater === 'function') {
        sorting = updater(sorting);
      } else {
        sorting = updater;
      }
    },
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
    getFilteredRowModel: getFilteredRowModel(),
  });
</script>

{#snippet returnCell(value: number | null)}
  {#if value === null}
    <span class="text-muted-foreground">-</span>
  {:else}
    <span
      class={cn(
        value > 0
          ? 'text-green-600 dark:text-green-400'
          : value < 0
            ? 'text-red-600 dark:text-red-400'
            : '',
      )}
    >
      {(value * 100).toFixed(2)}%
    </span>
  {/if}
{/snippet}

<div class="rounded-md border">
  <Table.Root>
    <Table.Header>
      {#each table.getHeaderGroups() as headerGroup}
        <Table.Row>
          {#each headerGroup.headers as header}
            <Table.Head>
              {#if !header.isPlaceholder}
                <div
                  role="button"
                  tabindex="0"
                  class={cn(
                    header.column.getCanSort() &&
                      'flex items-center gap-2 cursor-pointer select-none',
                  )}
                  onclick={header.column.getToggleSortingHandler()}
                  onkeydown={(e) =>
                    e.key === 'Enter' &&
                    header.column.getToggleSortingHandler()?.(e)}
                >
                  <FlexRender
                    content={header.column.columnDef.header}
                    context={header.getContext()}
                  />
                  {#if header.column.getCanSort()}
                    <ArrowUpDown class="h-4 w-4" />
                  {/if}
                </div>
              {/if}
            </Table.Head>
          {/each}
        </Table.Row>
      {/each}
    </Table.Header>
    <Table.Body>
      {#each table.getRowModel().rows as row}
        <Table.Row
          class="cursor-pointer hover:bg-muted/50"
          onclick={() => onRowClick?.(row.original)}
        >
          {#each row.getVisibleCells() as cell}
            <Table.Cell>
              {#if cell.column.id === 'actual_t1d_return' || cell.column.id === 'actual_t7d_return'}
                {@render returnCell(cell.getValue() as number | null)}
              {:else}
                <FlexRender
                  content={cell.column.columnDef.cell}
                  context={cell.getContext()}
                />
              {/if}
            </Table.Cell>
          {/each}
        </Table.Row>
      {:else}
        <Table.Row>
          <Table.Cell colspan={columns.length} class="h-24 text-center">
            No filings found.
          </Table.Cell>
        </Table.Row>
      {/each}
    </Table.Body>
  </Table.Root>
</div>
