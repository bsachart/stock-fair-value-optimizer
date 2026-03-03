<script lang="ts">
  import { invalidate } from '$app/navigation';
  import { api } from '$lib/api';
  import { toast } from 'svelte-sonner';
  import * as Dialog from '$lib/components/ui/dialog/index.js';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import { Label } from '$lib/components/ui/label';

  let {
    open = $bindable(false),
    editingId = null,
    initialName = '',
    initialPrompt = '',
    onSaveSuccess = () => {},
    onConflict = () => {},
  }: {
    open: boolean;
    editingId?: string | null;
    initialName?: string;
    initialPrompt?: string;
    onSaveSuccess?: () => void;
    onConflict?: (id: string) => void;
  } = $props();

  let name = $state('');
  let systemPrompt = $state('');
  let isSubmitting = $state(false);

  $effect(() => {
    if (open) {
      name = initialName;
      systemPrompt = initialPrompt;
    }
  });

  async function handleSubmit(e: Event) {
    e.preventDefault();
    if (!systemPrompt.trim()) return;

    isSubmitting = true;
    try {
      await api.createPrompt({
        name: name || undefined,
        system_prompt: systemPrompt,
      });
      toast.success(
        editingId
          ? 'Prompt cloned successfully'
          : 'Prompt created successfully',
      );
      name = '';
      systemPrompt = '';
      open = false;
      onSaveSuccess();
      await invalidate('api:prompts');
    } catch (err: any) {
      if (
        err.status === 409 ||
        err.message?.toLowerCase().includes('already exists')
      ) {
        toast.error('This prompt already exists in your library!', {
          duration: 5000,
        });
        if (err.detail?.conflicting_id) {
          onConflict(err.detail.conflicting_id);
          open = false;
        }
      } else {
        toast.error(err.message || 'Failed to save prompt');
      }
    } finally {
      isSubmitting = false;
    }
  }
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="max-w-4xl max-h-[90vh] overflow-y-auto w-[90vw]">
    <Dialog.Header>
      <Dialog.Title>{editingId ? 'Clone Prompt' : 'New Prompt'}</Dialog.Title>
      <Dialog.Description>
        Write or modify a system prompt. The prompt will be saved as a new
        version.
      </Dialog.Description>
    </Dialog.Header>

    <form onsubmit={handleSubmit} class="space-y-6 py-4">
      <div class="space-y-2">
        <Label for="name">Name (optional)</Label>
        <Input
          id="name"
          bind:value={name}
          placeholder="e.g. Base Quant Model v2"
        />
      </div>

      <div class="space-y-2">
        <Label for="systemPrompt">System Prompt</Label>
        <Textarea
          id="systemPrompt"
          bind:value={systemPrompt}
          placeholder="You are a quantitative analyst..."
          class="min-h-[400px] font-mono text-sm resize-y"
          required
        />
      </div>

      <div class="flex justify-end gap-3 pt-4 border-t border-border/40">
        <Button
          type="button"
          variant="outline"
          onclick={() => {
            open = false;
          }}
          disabled={isSubmitting}
        >
          Cancel
        </Button>
        <Button type="submit" disabled={isSubmitting || !systemPrompt.trim()}>
          {isSubmitting
            ? 'Saving...'
            : editingId
              ? 'Clone Prompt'
              : 'Create Prompt'}
        </Button>
      </div>
    </form>
  </Dialog.Content>
</Dialog.Root>
