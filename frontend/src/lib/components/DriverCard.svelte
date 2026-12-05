<script lang="ts">
  import type { DriverNotes } from '../types/DriverNotes';

  interface Props {
    title: string;
    metric: string;
    notes: DriverNotes;
    onchange: (next: DriverNotes) => void;
  }

  let { title, metric, notes, onchange }: Props = $props();
  let editing = $state(false);
  let tailwindText = $state('');
  let headwindText = $state('');
  let rationaleText = $state('');

  function startEdit() {
    tailwindText = notes.tailwinds.join('\n');
    headwindText = notes.headwinds.join('\n');
    rationaleText = notes.rationale;
    editing = true;
  }

  function applyEdit() {
    onchange({
      tailwinds: tailwindText.split('\n').map((s) => s.trim()).filter(Boolean),
      headwinds: headwindText.split('\n').map((s) => s.trim()).filter(Boolean),
      rationale: rationaleText.trim(),
    });
    editing = false;
  }
</script>

<div class="card driver-card">
  <div class="card-head">
    <div>
      <h3>{title}</h3>
      <span class="metric">{metric}</span>
    </div>
    {#if editing}
      <div class="btn-row">
        <button class="btn-sm primary" onclick={applyEdit}>Done</button>
        <button class="btn-sm" onclick={() => (editing = false)}>Cancel</button>
      </div>
    {:else}
      <button class="btn-sm" onclick={startEdit}>Edit</button>
    {/if}
  </div>

  {#if editing}
    <label class="field">
      <span>Tailwinds (one per line)</span>
      <textarea rows="3" bind:value={tailwindText} placeholder="Drivers pushing this metric up..."></textarea>
    </label>
    <label class="field">
      <span>Headwinds (one per line)</span>
      <textarea rows="3" bind:value={headwindText} placeholder="Risks dragging this metric down..."></textarea>
    </label>
    <label class="field">
      <span>Rationale</span>
      <textarea rows="2" bind:value={rationaleText} placeholder="Why this assumption is reasonable..."></textarea>
    </label>
  {:else}
    <div class="cols">
      <div>
        <div class="tag up">Tailwinds</div>
        {#if notes.tailwinds.length > 0}
          <ul>
            {#each notes.tailwinds as item}
              <li>{item}</li>
            {/each}
          </ul>
        {:else}
          <p class="empty">None recorded yet. Prefill via Gemini in Antigravity or click Edit.</p>
        {/if}
      </div>
      <div>
        <div class="tag down">Headwinds</div>
        {#if notes.headwinds.length > 0}
          <ul>
            {#each notes.headwinds as item}
              <li>{item}</li>
            {/each}
          </ul>
        {:else}
          <p class="empty">None recorded yet.</p>
        {/if}
      </div>
    </div>
    {#if notes.rationale}
      <p class="rationale">{notes.rationale}</p>
    {/if}
  {/if}
</div>

<style>
  .driver-card {
    display: flex;
    flex-direction: column;
    gap: 0.7rem;
  }
  .metric {
    font-size: 0.8rem;
    color: var(--accent);
    font-variant-numeric: tabular-nums;
  }
  .cols {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.75rem;
  }
  .tag {
    font-size: 0.72rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    margin-bottom: 0.35rem;
  }
  .tag.up { color: #34d399; }
  .tag.down { color: #fb7185; }
  ul {
    margin: 0;
    padding-left: 1rem;
    font-size: 0.84rem;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }
  .empty {
    margin: 0;
    font-size: 0.8rem;
    color: var(--muted);
  }
  .rationale {
    margin: 0;
    padding-top: 0.6rem;
    border-top: 1px solid var(--border);
    font-size: 0.84rem;
    color: var(--muted);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    font-size: 0.78rem;
    color: var(--muted);
  }
  textarea {
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    color: var(--text);
    padding: 0.45rem;
    font: inherit;
    resize: vertical;
  }
  .btn-row {
    display: flex;
    gap: 0.35rem;
  }
</style>
