<script lang="ts">
  import type { EntryInfo } from "$lib/types";
  import Icon from "./Icon.svelte";

  let {
    entries,
    selected,
    onselect,
  }: {
    entries: EntryInfo[];
    selected: string | null;
    onselect: (uuid: string) => void;
  } = $props();
</script>

<nav class="vault-list">
  {#if entries.length === 0}
    <div class="empty-state">
      <Icon name="info" />
      <div>
        <strong>Aucune entrée</strong>
        <span>Créez-en une nouvelle pour commencer.</span>
      </div>
    </div>
  {/if}
  {#each entries as entry (entry.uuid)}
    <button
      class="vault-row"
      class:active={entry.uuid === selected}
      onclick={() => onselect(entry.uuid)}
    >
      <span class="vault-icon" aria-hidden="true">
        {(entry.title.trim().charAt(0) || "?").toUpperCase()}
      </span>
      <span class="vault-copy">
        <strong>{entry.title || "(sans titre)"}</strong>
        <span>{entry.username || entry.group || " "}</span>
      </span>
      {#if entry.group}
        <span class="vault-tag">
          {(entry.group.split("/").pop() ?? "").toUpperCase()}
        </span>
      {/if}
    </button>
  {/each}
</nav>

<style>
  .vault-list {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
    overflow-y: auto;
  }

  .vault-row {
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr) auto;
    gap: 10px;
    align-items: center;
    min-height: 56px;
    padding: 8px 16px;
    border: 0;
    border-top: 1px solid color-mix(in srgb, var(--outline-variant) 60%, transparent);
    background: transparent;
    color: var(--on-surface);
    text-align: left;
    transition: background var(--duration) var(--ease);
  }

  .vault-row:hover {
    background: color-mix(in srgb, var(--on-surface) 5%, transparent);
  }

  .vault-row.active {
    background: var(--primary-container);
    color: var(--on-primary-container);
    box-shadow: inset 3px 0 0 var(--primary);
  }

  .vault-icon {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: var(--radius-sm);
    background: var(--secondary-container);
    color: var(--on-secondary-container);
    font-size: 0.8rem;
    font-weight: 600;
  }

  .vault-row.active .vault-icon {
    background: var(--surface);
    color: var(--primary);
  }

  .vault-copy {
    min-width: 0;
  }

  .vault-copy strong {
    display: block;
    overflow: hidden;
    font-size: 0.85rem;
    font-weight: 600;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .vault-copy span {
    display: block;
    overflow: hidden;
    color: var(--on-surface-variant);
    font-size: 0.72rem;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .vault-row.active .vault-copy span {
    color: color-mix(in srgb, var(--on-primary-container) 72%, transparent);
  }

  .vault-tag {
    padding: 3px 6px;
    border-radius: var(--radius-pill);
    background: var(--surface-container-high);
    color: var(--on-surface-variant);
    font-family: var(--font-mono);
    font-size: 0.58rem;
    letter-spacing: 0.04em;
  }

  .vault-row.active .vault-tag {
    background: var(--surface);
    color: var(--primary);
  }

  .empty-state {
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 16px;
    padding: 14px;
    border: 1px dashed var(--outline-variant);
    border-radius: var(--radius-sm);
    color: var(--on-surface-variant);
  }

  .empty-state :global(.icon) {
    width: 22px;
    height: 22px;
  }

  .empty-state strong {
    display: block;
    color: var(--on-surface);
    font-size: 0.8rem;
  }

  .empty-state span {
    display: block;
    margin-top: 2px;
    font-size: 0.72rem;
  }
</style>
