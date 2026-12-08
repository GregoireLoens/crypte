<script lang="ts">
  import type { EntryInfo } from "$lib/types";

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

<nav class="list panel">
  {#if entries.length === 0}
    <p class="muted empty">Aucune entrée.</p>
  {/if}
  {#each entries as entry (entry.uuid)}
    <button
      class="item"
      class:selected={entry.uuid === selected}
      onclick={() => onselect(entry.uuid)}
    >
      <span class="title">{entry.title || "(sans titre)"}</span>
      {#if entry.username}
        <span class="muted sub">{entry.username}</span>
      {/if}
      {#if entry.group}
        <span class="muted group">{entry.group}</span>
      {/if}
    </button>
  {/each}
</nav>

<style>
  .list {
    display: flex;
    flex-direction: column;
    overflow-y: auto;
    padding: 0.4rem;
    gap: 2px;
  }

  .item {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.1rem;
    text-align: left;
    border: none;
    background: transparent;
    padding: 0.55rem 0.7rem;
    border-radius: 8px;
  }

  .item:hover {
    background: var(--bg-hover);
  }

  .item.selected {
    background: var(--bg-selected);
  }

  .title {
    font-weight: 600;
  }

  .sub,
  .group {
    font-size: 0.78rem;
  }

  .empty {
    padding: 1rem;
    text-align: center;
  }
</style>