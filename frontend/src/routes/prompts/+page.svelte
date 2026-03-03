<script lang="ts">
  import { invalidate } from '$app/navigation';
  import { Button } from '$lib/components/ui/button';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import TruncatedText from '$lib/components/TruncatedText.svelte';
  import PromptEditorDialog from '$lib/components/PromptEditorDialog.svelte';
  import { api } from '$lib/api';
  import { toast } from 'svelte-sonner';
  import { Plus } from 'lucide-svelte';

  let { data } = $props();

  let isDialogOpen = $state(false);
  let editingId = $state<string | null>(null);
  let initialName = $state('');
  let initialPrompt = $state('');

  function openNewPrompt() {
    editingId = null;
    initialName = '';
    initialPrompt = '';
    isDialogOpen = true;
  }

  function editPrompt(p: any) {
    initialName = `${p.name} (Clone)`;
    initialPrompt = p.system_prompt;
    editingId = p.id;
    isDialogOpen = true;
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

  function handleConflict(id: string) {
    setTimeout(() => {
      const el = document.getElementById(`prompt-${id}`);
      if (el) {
        el.scrollIntoView({ behavior: 'smooth', block: 'center' });
        el.classList.add(
          'ring-2',
          'ring-destructive',
          'ring-offset-2',
          'transition-all',
          'duration-500',
        );
        setTimeout(() => {
          el.classList.remove('ring-2', 'ring-destructive', 'ring-offset-2');
        }, 2500);
      }
    }, 100);
  }
</script>

<div class="flex justify-between items-start md:items-end mb-6">
  <PageHeader
    title="Prompts"
    description="Manage system prompts for LLM predictions. Editing creates a new version to preserve history."
  />
  <Button onclick={openNewPrompt} class="shrink-0 gap-2">
    <Plus class="w-4 h-4" />
    <span class="hidden sm:inline">Create Prompt</span>
  </Button>
</div>

<div class="space-y-4 max-w-5xl mx-auto w-full">
  {#each data.prompts as p}
    <div
      id="prompt-{p.id}"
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
            {#if p.prediction_count > 0}
              <span class="text-muted-foreground/30">•</span>
              <span
                class="text-xs text-muted-foreground bg-secondary/70 px-2 rounded-full py-0.5"
                title="{p.model_count} models, {p.filing_count} filings"
              >
                {p.prediction_count} predictions
              </span>
            {/if}
          </div>
        </div>
        <div
          class="flex shrink-0 gap-2 opacity-0 group-hover:opacity-100 transition-opacity focus-within:opacity-100"
        >
          <Button variant="secondary" size="sm" onclick={() => editPrompt(p)}>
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
      <div class="bg-muted/50 p-4 rounded-md border border-border/50">
        <TruncatedText text={p.system_prompt} maxLength={200} />
      </div>
    </div>
  {:else}
    <div
      class="text-center p-12 text-muted-foreground border rounded-lg border-dashed max-w-5xl mx-auto"
    >
      No prompts found. Create one to get started!
    </div>
  {/each}
</div>

<PromptEditorDialog
  bind:open={isDialogOpen}
  {editingId}
  {initialName}
  {initialPrompt}
  onConflict={handleConflict}
/>
