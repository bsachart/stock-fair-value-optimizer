<script lang="ts">
  import { Checkbox } from '$lib/components/ui/checkbox';
  import { Label } from '$lib/components/ui/label';
  import type { ModelInfo } from '$lib/types';

  let {
    models,
    selectedIds = $bindable(),
  }: {
    models: ModelInfo[];
    selectedIds: string[];
  } = $props();

  function toggleModel(id: string, checked: boolean) {
    if (checked) {
      selectedIds = [...selectedIds, id];
    } else {
      selectedIds = selectedIds.filter((m) => m !== id);
    }
  }
</script>

<div class="space-y-2">
  <Label>Models ({selectedIds.length} selected)</Label>
  <div
    class="grid grid-cols-1 gap-2 max-h-48 overflow-y-auto border rounded-md p-2 bg-muted/20"
  >
    {#each models as model}
      <div class="flex items-center space-x-2">
        <Checkbox
          id={model.id}
          checked={selectedIds.includes(model.id)}
          onCheckedChange={(checked: boolean | 'indeterminate') =>
            toggleModel(model.id, !!checked)}
        />
        <Label
          for={model.id}
          class="text-xs truncate cursor-pointer"
          title={model.id}
        >
          {model.name}
        </Label>
      </div>
    {:else}
      <p class="text-xs text-muted-foreground p-2 text-center">
        No models available
      </p>
    {/each}
  </div>
</div>
