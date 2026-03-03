<script lang="ts">
  import {
    createTable,
    FlexRender,
    getCoreRowModel,
    getSortedRowModel,
    getFilteredRowModel,
    getPaginationRowModel,
    type ColumnDef,
    type SortingState,
    type PaginationState,
  } from '@tanstack/svelte-table';
  import * as Table from '$lib/components/ui/table';
  import { Button } from '$lib/components/ui/button';
  import { cn } from '$lib/utils';
  import { ArrowUpDown, ChevronLeft, ChevronRight } from 'lucide-svelte';
  import type { FilingRecord } from '$lib/types';
  import ReturnCell from './ReturnCell.svelte';

  let {
    filings = [],
    onRowClick,
  }: {
    filings: FilingRecord[];
    onRowClick?: (filing: FilingRecord) => void;
  } = $props();

  let sorting = $state<SortingState>([{ id: 'filing_date', desc: true }]);
  let pagination = $state<PaginationState>({ pageIndex: 0, pageSize: 15 });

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
      meta: { align: 'right' },
    },
    {
      accessorKey: 'actual_t7d_return',
      header: 'T+7 Day',
      meta: { align: 'right' },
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
      get pagination() {
        return pagination;
      },
    },
    onSortingChange: (updater: any) => {
      if (typeof updater === 'function') {
        sorting = updater(sorting);
      } else {
        sorting = updater;
      }
    },
    onPaginationChange: (updater: any) => {
      if (typeof updater === 'function') {
        pagination = updater(pagination);
      } else {
        pagination = updater;
      }
    },
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
    getFilteredRowModel: getFilteredRowModel(),
    getPaginationRowModel: getPaginationRowModel(),
  });

  const rowStart = $derived(pagination.pageIndex * pagination.pageSize + 1);
  const rowEnd = $derived(
    Math.min((pagination.pageIndex + 1) * pagination.pageSize, filings.length),
  );
</script>

<div class="space-y-3">
  <div class="rounded-md border">
    <Table.Root>
      <Table.Header>
        {#each table.getHeaderGroups() as headerGroup}
          <Table.Row>
            {#each headerGroup.headers as header}
              <Table.Head
                class={(header.column.columnDef.meta as any)?.align === 'right'
                  ? 'text-right'
                  : ''}
              >
                {#if !header.isPlaceholder}
                  <div
                    role="button"
                    tabindex="0"
                    class={cn(
                      header.column.getCanSort() &&
                        'flex items-center gap-2 cursor-pointer select-none',
                      (header.column.columnDef.meta as any)?.align ===
                        'right' && 'justify-end',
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
                  <ReturnCell value={cell.getValue() as number | null} />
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

  {#if filings.length > pagination.pageSize}
    <div class="flex items-center justify-between px-2">
      <p class="text-sm text-muted-foreground">
        Showing {rowStart}–{rowEnd} of {filings.length} filings
      </p>
      <div class="flex items-center gap-2">
        <Button
          variant="outline"
          size="sm"
          onclick={() => table.previousPage()}
          disabled={!table.getCanPreviousPage()}
        >
          <ChevronLeft class="h-4 w-4 mr-1" />
          Prev
        </Button>
        <span class="text-sm text-muted-foreground font-medium tabular-nums">
          {pagination.pageIndex + 1} / {table.getPageCount()}
        </span>
        <Button
          variant="outline"
          size="sm"
          onclick={() => table.nextPage()}
          disabled={!table.getCanNextPage()}
        >
          Next
          <ChevronRight class="h-4 w-4 ml-1" />
        </Button>
      </div>
    </div>
  {/if}
</div>
