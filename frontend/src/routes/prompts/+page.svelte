<script lang="ts">
  import { invalidate } from '$app/navigation';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import { Label } from '$lib/components/ui/label';
  import { api } from '$lib/api';
  import { toast } from 'svelte-sonner';

  let { data } = $props();

  let name = $state('');
  let systemPrompt = $state('');
  let isSubmitting = $state(false);

  let editingId = $state<string | null>(null);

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
      editingId = null;
      await invalidate('api:prompts');
    } catch (err: any) {
      toast.error(err.message || 'Failed to save prompt');
    } finally {
      isSubmitting = false;
    }
  }

  function editPrompt(p: any) {
    name = `${p.name} (Clone)`;
    systemPrompt = p.system_prompt;
    editingId = p.id;
    window.scrollTo({ top: 0, behavior: 'smooth' });
  }

  async function deletePrompt(id: string) {
    if (!confirm('Are you sure you want to delete this prompt?')) return;
    try {
      await api.deletePrompt(id);
      toast.success('Prompt deleted');
      await invalidate('api:prompts');
    } catch (err: any) {
      toast.error(err.message || 'Failed to delete prompt');
    }
  }
</script>

<div class="container space-y-8 max-w-6xl">
  <div class="flex items-center justify-between">
    <div>
      <h1 class="text-3xl font-bold tracking-tight">Prompts</h1>
      <p class="text-muted-foreground mt-2">
        Manage system prompts for LLM predictions. Editing an existing prompt
        creates a new version to preserve history.
      </p>
    </div>
  </div>

  <div class="grid gap-8 md:grid-cols-[400px_1fr]">
    <!-- Form Side -->
    <div class="space-y-6 md:sticky md:top-24 self-start">
      <div class="rounded-lg border bg-card text-card-foreground shadow-sm">
        <div class="flex flex-col space-y-1.5 p-6 pb-4">
          <h3 class="font-semibold leading-none tracking-tight">
            {editingId ? 'Clone Prompt' : 'New Prompt'}
          </h3>
        </div>
        <div class="p-6 pt-0">
          <form onsubmit={handleSubmit} class="space-y-4">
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
                class="min-h-[250px] font-mono text-xs"
                required
              />
            </div>

            <div class="flex gap-2">
              <Button
                type="submit"
                disabled={isSubmitting || !systemPrompt.trim()}
                class="flex-1 w-full"
              >
                {isSubmitting
                  ? 'Saving...'
                  : editingId
                    ? 'Clone Prompt'
                    : 'Create Prompt'}
              </Button>
              {#if editingId}
                <Button
                  type="button"
                  variant="outline"
                  onclick={() => {
                    editingId = null;
                    name = '';
                    systemPrompt = '';
                  }}>Cancel</Button
                >
              {/if}
            </div>
          </form>
        </div>
      </div>
    </div>

    <!-- List Side -->
    <div class="space-y-4">
      {#each data.prompts as p}
        <div
          class="rounded-lg border bg-card text-card-foreground shadow-sm p-6 relative group transition-colors hover:border-border/80 outline-none focus-within:ring-2 focus-within:ring-ring"
        >
          <div class="flex justify-between items-start mb-4 gap-4">
            <div>
              <h3 class="font-semibold text-lg">{p.name}</h3>
              <div
                class="text-sm text-muted-foreground flex flex-wrap items-center gap-2 mt-1.5"
              >
                <span
                  class="font-mono bg-muted/50 px-1.5 py-0.5 rounded text-[11px] border"
                  >{p.id.split('-')[0]}</span
                >
                <span class="text-muted-foreground/30">•</span>
                <span
                  >{new Date(p.created_at).toLocaleDateString(undefined, {
                    year: 'numeric',
                    month: 'short',
                    day: 'numeric',
                  })}</span
                >
                <span class="text-muted-foreground/30">•</span>
                <span>{p.content_length} chars</span>
              </div>
            </div>
            <div
              class="flex shrink-0 gap-2 opacity-0 group-hover:opacity-100 transition-opacity focus-within:opacity-100"
            >
              <Button
                variant="secondary"
                size="sm"
                onclick={() => editPrompt(p)}
              >
                Clone
              </Button>
              <Button
                variant="destructive"
                size="sm"
                onclick={() => deletePrompt(p.id)}
                disabled={p.id === 'default'}
              >
                Delete
              </Button>
            </div>
          </div>
          <div
            class="bg-muted/50 p-4 rounded-md overflow-x-auto max-h-[300px] overflow-y-auto border border-border/50"
          >
            <pre
              class="text-xs font-mono text-muted-foreground whitespace-pre-wrap leading-relaxed">{p.system_prompt}</pre>
          </div>
        </div>
      {:else}
        <div
          class="text-center p-12 text-muted-foreground border rounded-lg border-dashed"
        >
          No prompts found. Create one to get started!
        </div>
      {/each}
    </div>
  </div>
</div>
