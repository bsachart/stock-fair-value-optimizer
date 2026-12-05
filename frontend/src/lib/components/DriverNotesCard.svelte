<script lang="ts">
  import type { DriverNotes } from "../types/DriverNotes";

  interface Props {
    title: string;
    subtitle: string;
    notes: DriverNotes;
    onchange: (updated: DriverNotes) => void;
  }

  let { title, subtitle, notes, onchange }: Props = $props();

  let newTailwind = $state("");
  let newHeadwind = $state("");

  function addItem(kind: "tailwinds" | "headwinds") {
    const raw = (kind === "tailwinds" ? newTailwind : newHeadwind).trim();
    if (!raw) return;
    onchange({ ...notes, [kind]: [...notes[kind], raw] });
    if (kind === "tailwinds") newTailwind = "";
    else newHeadwind = "";
  }

  function removeItem(kind: "tailwinds" | "headwinds", idx: number) {
    onchange({ ...notes, [kind]: notes[kind].filter((_, i) => i !== idx) });
  }
</script>

<section class="driver-card">
  <header class="driver-header">
    <div>
      <h3>{title}</h3>
      <span class="subtitle">{subtitle}</span>
    </div>
  </header>

  <div class="lists">
    <div class="list-col">
      <div class="list-title pos">Tailwinds</div>
      {#if notes.tailwinds.length === 0}
        <p class="empty">No tailwinds noted yet.</p>
      {:else}
        <ul>
          {#each notes.tailwinds as item, idx}
            <li>
              <span>{item}</span>
              <button type="button" class="x-btn" onclick={() => removeItem("tailwinds", idx)} aria-label="Remove">×</button>
            </li>
          {/each}
        </ul>
      {/if}
      <form class="add-row" onsubmit={(e) => { e.preventDefault(); addItem("tailwinds"); }}>
        <input type="text" bind:value={newTailwind} placeholder="Add tailwind..." />
        <button type="submit">+</button>
      </form>
    </div>

    <div class="list-col">
      <div class="list-title neg">Headwinds</div>
      {#if notes.headwinds.length === 0}
        <p class="empty">No headwinds noted yet.</p>
      {:else}
        <ul>
          {#each notes.headwinds as item, idx}
            <li>
              <span>{item}</span>
              <button type="button" class="x-btn" onclick={() => removeItem("headwinds", idx)} aria-label="Remove">×</button>
            </li>
          {/each}
        </ul>
      {/if}
      <form class="add-row" onsubmit={(e) => { e.preventDefault(); addItem("headwinds"); }}>
        <input type="text" bind:value={newHeadwind} placeholder="Add headwind..." />
        <button type="submit">+</button>
      </form>
    </div>
  </div>

  <label class="rationale">
    <span>Rationale</span>
    <textarea
      rows="2"
      value={notes.rationale}
      oninput={(e) => onchange({ ...notes, rationale: e.currentTarget.value })}
      placeholder="Why these assumptions make sense..."
    ></textarea>
  </label>
</section>

<style>
  .driver-card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 0.9rem 1rem;
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }
  .driver-header h3 {
    margin: 0;
    font-size: 0.95rem;
  }
  .subtitle {
    font-size: 0.78rem;
    color: var(--muted);
  }
  .lists {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.75rem;
  }
  .list-col {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }
  .list-title {
    font-size: 0.75rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .pos { color: var(--pos); }
  .neg { color: var(--neg); }
  .empty {
    margin: 0;
    font-size: 0.78rem;
    color: var(--muted);
    font-style: italic;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }
  li {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 0.4rem;
    font-size: 0.82rem;
    background: var(--surface-alt);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.3rem 0.5rem;
  }
  .x-btn {
    background: none;
    border: none;
    color: var(--muted);
    cursor: pointer;
    padding: 0 0.2rem;
    line-height: 1;
  }
  .x-btn:hover { color: var(--neg); }
  .add-row {
    display: flex;
    gap: 0.3rem;
  }
  .add-row input {
    flex: 1;
    min-width: 0;
    font-size: 0.78rem;
    padding: 0.3rem 0.5rem;
  }
  .add-row button {
    padding: 0.25rem 0.55rem;
    font-size: 0.82rem;
  }
  .rationale {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    font-size: 0.75rem;
    color: var(--muted);
  }
  textarea {
    width: 100%;
    resize: vertical;
    font-family: inherit;
    font-size: 0.82rem;
  }
</style>
