<script lang="ts">
  import { Dialog as SheetPrimitive } from 'bits-ui';
  import type { ComponentProps } from 'svelte';

  let { ...restProps }: ComponentProps<typeof SheetPrimitive.Root> = $props();
</script>

<SheetPrimitive.Root {...restProps} />
